# Pause menu, saves, settings, restart

Approved by the user on 2026-12-29. Reason: during testing, settings, saving and
loading (including the program code) were missing, and there was a complete
restart that deletes the old code.

## Menu
Weiter [Continue], Speichern [Save], Laden [Load], Einstellungen [Settings],
Kompletter Neustart [Full restart], Beenden [Quit]. Operated with the mouse and
with the arrow keys, Enter, Esc (back or continue).

- Esc opens it in the ship view, on the map and after a crash. If the terminal is
  open, the first Esc only closes the terminal.
- While it is open, everything stands still: flight, battery, scanner, explosion.
  No key and no click reaches the game behind it. The player's own pause (space
  bar) remains unaffected.
- Also in the normal game; there without code. Each mode sees only its own saves.

## Saves
Five fixed slots and „Automatisch“ [“Automatic”], per mode. One JSON file per slot
in `spielstaende/` (gitignored; `FLIPBURN_SPIELSTAENDE` replaces the folder),
written via a temporary file and renaming, with a version number.

Contents: time, flight bit-exact, view; in the learning mode also progress,
battery, active tab, and for each system the text of the file and the unsaved
text in the terminal.

- Loaded, the ship continues flying bit-identically, as it would have without saving.
- After a crash no flight is saved: when loaded it starts afresh, and the menu says so.
- Loading: first read everything and check it, then move the current state to
  „Automatisch“, then replace. If either of the first two steps fails, everything
  stays as it is. This way „Automatisch“ itself can be loaded (the two swap).
- After loading, the menu stays open; „Weiter“ [“Continue”] works as soon as the
  code has compiled. Otherwise the ship would briefly fly without the player's programs.
- On quitting (menu, closing the window) the state is also saved to „Automatisch“.
- An untouched learning mode (no progress, template everywhere) never overwrites
  „Automatisch“, otherwise the old state would be gone after a restart and quit.
- Broken or foreign files are called „nicht lesbar“ [“unreadable”], never „leer“ [“empty”].
- Overwriting, loading and deleting ask for confirmation.
- Time as „vor 5 min“ [“5 min ago”]: local time is not available without a further dependency.

## Full restart
Query with „Vorher speichern“ [“Save first”], „Alles löschen“ [“Delete everything”],
„Abbrechen“ [“Cancel”]; Abbrechen [Cancel] is preselected. Deletes permanently in
`programme/`: program files, `.sicherung`, `.alt`, `.vorher`, the old German names,
`fortschritt.json`, and all of that in `alt-<number>` folders. Only known names:
the player's own files remain; a folder is removed only if it is empty afterwards;
links are not followed. Saves remain. Afterwards chapter 1 begins with a new flight,
without starting the program. In the normal game only the flight starts over; the
files remain untouched. The argument `neu` still only moves things.

## Settings
`einstellungen.json` (gitignored; `FLIPBURN_EINSTELLUNGEN`), effective immediately,
for all saves: full screen, VSync, shadows (off/on), anti-aliasing (off/2x/4x), size
of the displays (80 to 140 %), font size in the terminal (80 to 160 %), mouse
sensitivity (50 to 200 %), performance display. The defaults look as they did
before. For images and measurements (`FLIPBURN_SCREENSHOT`) the defaults apply if
no `FLIPBURN_EINSTELLUNGEN` is set. Unreadable values fall back to the default;
numbers are clamped.

## Discarded
Saving only code and progress (flight gone after loading); any number of named
saves (more operation, possible later); a folder per save (not writable in one go).

## Interfaces
```rust
// sim: read and write the Vessel with its core, route and clock losslessly,
// without dependencies. Recalculate the track (Track) from the plan.
// mission::save
impl Voyage {
    pub fn to_json(&self) -> Option<serde_json::Value>;      // None after a crash
    pub fn from_json(v: &serde_json::Value) -> Result<Voyage, String>;
}
// mission::settings
pub struct Settings { pub fullscreen: bool, pub vsync: bool, pub shadows: bool,
    pub antialiasing: u8, pub ui_scale: u16, pub code_scale: u16, pub mouse: u16,
    pub performance: bool }
impl Settings { pub fn load(&Path) -> Self; pub fn save(&self, &Path) -> io::Result<()>; }
// bord::saves
pub enum Mode { Outage, Free }
pub enum Slot { Auto, Number(u8) }            // 1 to 5
pub struct Learning { progress, charge: f64, active: System, programs: Vec<ProgramText> }
pub struct ProgramText { system, file: Option<String>, unsaved: Option<Unsaved> }
pub struct SaveGame { saved_at: u64, flight: Option<Value>, view: Value, learning: Option<Learning> }
pub enum SlotState { Empty, Unreadable(String), Used(SaveGame) }
pub fn read_slot(folder, Mode, Slot) -> SlotState;
pub fn write_slot(folder, Mode, Slot, &SaveGame) -> io::Result<()>;
pub fn delete_slot(folder, Mode, Slot) -> io::Result<()>;
pub fn collect_programs(folder: &Path, documents) -> Vec<ProgramText>;
pub fn restore_programs(folder: &Path, &Learning) -> io::Result<()>; // files, .sicherung, progress
pub fn is_untouched(&Learning) -> bool;
pub fn age(saved_at: u64, now: u64) -> String;
pub fn erase(folder: &Path) -> io::Result<()>;
```

## Split
1. `sim` and `mission::save`. 2. `bord::saves` and `mission::settings`.
3. `game`: menu, connection, apply settings.
