//! All texts of the pause menu in one place, in both languages. Constants are [`lang::Text`],
//! functions fill in slot numbers and reasons in the current language.

use lang::{Text, t};

/// The line for the language reads the same in both, so that it can always be found.
pub const LANGUAGE: &str = "Sprache / Language";
/// The confirmation before deleting is reached from two pages.
pub const TITLE_DELETE: Text = Text::new("LÖSCHEN", "DELETE");

/// Line at the edge of the screen: how to open the menu.
pub const HINT: Text = Text::new("Esc: Menü", "Esc: Menu");

/// Title of the main page.
pub const TITLE_MAIN: Text = Text::new("PAUSE", "PAUSED");
/// Title of the page for saving.
pub const TITLE_SAVE: Text = Text::new("SPEICHERN", "SAVE");
/// Title of the page for loading.
pub const TITLE_LOAD: Text = Text::new("LADEN", "LOAD");
/// Title of the settings.
pub const TITLE_SETTINGS: Text = Text::new("EINSTELLUNGEN", "SETTINGS");
/// Title of the restart confirmation.
pub const TITLE_RESTART: Text = Text::new("KOMPLETTER NEUSTART", "FULL RESTART");
/// Title of the question after saving on quit failed.
pub const TITLE_QUIT: Text = Text::new("BEENDEN", "QUIT");

/// Close the menu.
pub const RESUME: Text = Text::new("Weiter", "Resume");
/// Button to the save page.
pub const SAVE: Text = Text::new("Speichern", "Save");
/// Button to the load page, and the confirmation to load.
pub const LOAD: Text = Text::new("Laden", "Load");
/// Button to the settings.
pub const SETTINGS: Text = Text::new("Einstellungen", "Settings");
/// Button that opens the help.
pub const HELP: Text = Text::new("Hilfe", "Help");
/// Button to the complete restart.
pub const RESTART: Text = Text::new("Kompletter Neustart", "Full Restart");
/// Quit the game.
pub const QUIT: Text = Text::new("Beenden", "Quit");
/// To the page before.
pub const BACK: Text = Text::new("Zurück", "Back");
/// Refuse a confirmation.
pub const CANCEL: Text = Text::new("Abbrechen", "Cancel");
/// Delete a slot.
pub const DELETE: Text = Text::new("Löschen", "Delete");
/// Confirm overwriting.
pub const OVERWRITE: Text = Text::new("Überschreiben", "Overwrite");
/// From the restart page to saving.
pub const SAVE_FIRST: Text = Text::new("Vorher speichern", "Save first");
/// Confirm the restart in learning mode: programs and progress are deleted.
pub const ERASE: Text = Text::new("Alles löschen", "Delete everything");
/// Confirm the restart of the flight.
pub const START_AGAIN: Text = Text::new("Neu beginnen", "Start over");
/// Confirm quitting without a save.
pub const QUIT_ANYWAY: Text = Text::new("Trotzdem beenden", "Quit anyway");

/// Name of slot 0.
pub const AUTO: Text = Text::new("Automatisch", "Autosave");
/// An unused slot.
pub const EMPTY: Text = Text::new("leer", "empty");
/// A slot whose file cannot be read.
pub const UNREADABLE: Text = Text::new("nicht lesbar", "unreadable");

/// Shown while the programs are compiled after loading.
pub const TRANSLATING: Text = Text::new("Programme werden übersetzt …", "Compiling programs …");
/// Explanation on the save page after a crash.
pub const NO_FLIGHT: Text = Text::new(
    "Nach dem Absturz wird kein Flug gespeichert: Geladen beginnt er von vorn.",
    "No flight is saved after a crash: after loading, it starts over.",
);
/// What the restart erases in learning mode.
pub const ERASE_WARNING: Text = Text::new(
    "Alle Programme und der Fortschritt werden endgültig gelöscht. Die \
     Spielstände bleiben. Danach beginnt Kapitel 1 mit neuem Flug.",
    "All programs and your progress will be deleted for good. Save slots are kept. Then chapter 1 begins with a new flight.",
);
/// What the restart does otherwise.
pub const START_WARNING: Text = Text::new(
    "Der Flug beginnt von vorn. Dateien und Spielstände bleiben.",
    "The flight starts over. Files and save slots are kept.",
);
/// Why quitting asks again.
pub const QUIT_WARNING: Text = Text::new(
    "Der jetzige Stand ließ sich nicht sichern.",
    "The current state could not be saved.",
);

/// Setting: full screen.
pub const FULLSCREEN: Text = Text::new("Vollbild", "Fullscreen");
/// Setting: vertical synchronisation.
pub const VSYNC: Text = Text::new("VSync", "VSync");
/// Setting: shadows.
pub const SHADOWS: Text = Text::new("Schatten", "Shadows");
/// Setting: anti-aliasing.
pub const ANTIALIASING: Text = Text::new("Kantenglättung", "Antialiasing");
/// Setting: size of the displays.
pub const UI_SCALE: Text = Text::new("Größe der Anzeigen", "HUD size");
/// Setting: size of the text in the terminal.
pub const CODE_SCALE: Text = Text::new("Schriftgröße im Terminal", "Terminal font size");
/// Setting: mouse sensitivity.
pub const MOUSE: Text = Text::new("Mausempfindlichkeit", "Mouse sensitivity");
/// Setting: lens flare, dust, nebulae, bloom and tint.
pub const EFFECTS: Text = Text::new("Effekte", "Effects");
/// Value of a setting with three steps: the middle one.
pub const LOW: Text = Text::new("niedrig", "low");
/// Value of a setting with three steps: the highest.
pub const HIGH: Text = Text::new("hoch", "high");
/// Setting: how often swarms of asteroids come.
pub const ASTEROIDS: Text = Text::new("Asteroiden", "Asteroids");
/// Setting: the map draws little and frees memory.
pub const SAVING_MAP: Text = Text::new("Sparsame Karte", "Saving map");
/// Setting: performance panel.
pub const PERFORMANCE: Text = Text::new("Leistungsanzeige", "Performance display");
/// Button to the page for sound.
pub const SOUND: Text = Text::new("Ton …", "Sound …");
/// Title of the page for sound.
pub const TITLE_SOUND: Text = Text::new("TON", "SOUND");
/// Setting: volume of everything.
pub const SOUND_TOTAL: Text = Text::new("Gesamtlautstärke", "Total volume");
/// Setting: volume of the sounds of the ship.
pub const SOUND_EFFECTS: Text = Text::new("Geräusche", "Sound effects");
/// Setting: volume of the music.
pub const SOUND_MUSIC: Text = Text::new("Musik", "Music");
/// Setting: what is heard while the window is not in front.
pub const SOUND_BACKGROUND: Text = Text::new("Im Hintergrund", "In background");
/// Value of that setting: nothing but the alarms.
pub const ALARMS_ONLY: Text = Text::new("nur Alarme", "alarms only");
/// Value of a switch that is on.
pub const ON: Text = Text::new("an", "on");
/// Value of a switch that is off.
pub const OFF: Text = Text::new("aus", "off");

/// Name of a slot: "Automatic" for 0, else its number.
pub fn slot(number: u8) -> String {
    if number == 0 {
        AUTO.get().into()
    } else {
        t!(format!("Platz {number}"), format!("Slot {number}"))
    }
}

/// Question before overwriting a slot.
pub fn ask_overwrite(number: u8) -> String {
    let slot = slot(number);
    t!(format!("{slot} überschreiben?"), format!("Overwrite {slot}?"))
}

/// Question before loading a slot.
pub fn ask_load(number: u8) -> String {
    let slot = slot(number);
    t!(
        format!("{slot} laden? Der jetzige Stand wandert vorher nach „{AUTO}“."),
        format!("Load {slot}? The current state moves to “{AUTO}” first.")
    )
}

/// Question before deleting a slot.
pub fn ask_delete(number: u8) -> String {
    let slot = slot(number);
    t!(format!("{slot} endgültig löschen?"), format!("Delete {slot} for good?"))
}

/// In the free game: how many of the three projects are solved.
pub fn projects(solved: usize) -> String {
    t!(format!("Vorhaben {solved}/3"), format!("projects {solved}/3"))
}

/// The current chapter; `None`: all done.
pub fn chapter(number: Option<usize>) -> String {
    number.map_or_else(
        || t!("alle Kapitel", "all chapters").into(),
        |n| t!(format!("Kapitel {n}"), format!("Chapter {n}")),
    )
}

/// Description of a save without a flight.
pub const WITHOUT_FLIGHT: Text = Text::new("ohne Flug", "no flight");

/// Description of a save with a flight: date and destination.
pub fn flight_label(date: &str, destination: &str) -> String {
    format!("{date} {destination}")
}

/// Message after saving; `crashed`: without a flight.
pub fn saved(number: u8, crashed: bool) -> String {
    let slot = slot(number);
    let text = t!(format!("Gespeichert in {slot}."), format!("Saved to {slot}."));
    let tail = t!(
        " Ohne Flug: Er beginnt nach dem Laden von vorn.",
        " Without a flight: it starts over after loading."
    );
    if crashed { text + tail } else { text }
}

/// Message after loading; `crashed`: the flight starts over.
pub fn loaded(number: u8, crashed: bool) -> String {
    let slot = slot(number);
    let text = t!(format!("Geladen: {slot}."), format!("Loaded: {slot}."));
    let tail = t!(" Der Flug beginnt von vorn.", " The flight starts over.");
    if crashed { text + tail } else { text }
}

/// Message after deleting a slot.
pub fn deleted(number: u8) -> String {
    let slot = slot(number);
    t!(format!("{slot} gelöscht."), format!("{slot} deleted."))
}

/// Message after erasing everything.
pub const ERASED: Text = Text::new(
    "Alles gelöscht. Mit „Weiter“ beginnt Kapitel 1.",
    "Everything deleted. “Resume” starts chapter 1.",
);
/// Message after restarting the flight.
pub const STARTED_AGAIN: Text = Text::new("Der Flug beginnt von vorn.", "The flight starts over.");

/// Message with the reason `why`: saving failed.
pub fn save_failed(why: &str) -> String {
    t!(format!("Nicht gespeichert: {why}"), format!("Not saved: {why}"))
}

/// Message with the reason `why`: loading failed.
pub fn load_failed(why: &str) -> String {
    t!(format!("Nicht geladen: {why}"), format!("Not loaded: {why}"))
}

/// Message with the reason `why`: deleting failed.
pub fn delete_failed(why: &str) -> String {
    t!(format!("Nicht gelöscht: {why}"), format!("Not deleted: {why}"))
}

/// Message with the reason `why`: not everything was erased.
pub fn erase_failed(why: &str) -> String {
    t!(format!("Nicht alles gelöscht: {why}"), format!("Not everything was deleted: {why}"))
}

/// Message with the reason `why`: loading failed after program files may already have been
/// replaced.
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

/// Message with the reason `why`: the settings could not be written.
pub fn settings_failed(why: &str) -> String {
    t!(format!("Einstellungen nicht gespeichert: {why}"), format!("Settings not saved: {why}"))
}
