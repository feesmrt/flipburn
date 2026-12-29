# Pausenmenü, Spielstände, Einstellungen, Neustart

Vom Nutzer am 29.12.2026 freigegeben. Anlass: Beim Testen fehlten Einstellungen,
Speichern und Laden (samt Programmcode) und ein kompletter Neustart, der den
alten Code löscht.

## Menü
Weiter, Speichern, Laden, Einstellungen, Kompletter Neustart, Beenden. Bedienbar
mit Maus und mit Pfeiltasten, Enter, Esc (zurück bzw. weiter).

- Esc öffnet es in Schiffsansicht, Karte und nach einem Absturz. Ist das
  Terminal offen, schließt das erste Esc nur das Terminal.
- Offen steht alles still: Flug, Batterie, Scanner, Explosion. Keine Taste und
  kein Klick erreicht das Spiel dahinter. Die Pause des Spielers (Leertaste)
  bleibt davon unberührt.
- Auch im normalen Spiel; dort ohne Code. Jeder Modus sieht nur seine Stände.

## Spielstände
Fünf feste Plätze und „Automatisch“, je Modus. Eine JSON-Datei je Platz in
`spielstaende/` (gitignored, `FLIPBURN_SPIELSTAENDE` ersetzt den Ordner), über
Temp-Datei und Umbenennen geschrieben, mit Versionsnummer.

Inhalt: Zeitpunkt, Flug bitgenau, Ansicht; im Lernmodus dazu Fortschritt,
Batterie, aktiver Reiter und je System der Text der Datei und der ungespeicherte
Text im Terminal.

- Geladen fliegt das Schiff bitgleich weiter wie ohne Speichern.
- Nach einem Absturz wird kein Flug gespeichert: Geladen beginnt er von vorn, das
  Menü sagt es.
- Laden: erst ganz lesen und prüfen, dann den jetzigen Stand nach „Automatisch“,
  dann ersetzen. Scheitert eines der ersten beiden, bleibt alles, wie es ist. So
  lässt sich auch „Automatisch“ selbst laden (die beiden tauschen).
- Nach dem Laden bleibt das Menü offen; „Weiter“ geht, sobald der Code
  übersetzt ist. Sonst flöge das Schiff kurz ohne die Programme des Spielers.
- Beim Beenden (Menü, Fenster schließen) ebenfalls nach „Automatisch“.
- Ein unberührter Lernmodus (kein Fortschritt, überall die Vorlage) überschreibt
  „Automatisch“ nie, sonst wäre nach Neustart und Beenden der alte Stand weg.
- Kaputte oder fremde Dateien heißen „nicht lesbar“, nie „leer“.
- Überschreiben, Laden und Löschen fragen nach.
- Zeit als „vor 5 min“: Die Ortszeit gibt es ohne weitere Abhängigkeit nicht.

## Kompletter Neustart
Rückfrage mit „Vorher speichern“, „Alles löschen“, „Abbrechen“; vorausgewählt ist
Abbrechen. Löscht endgültig in `programme/`: Programmdateien, `.sicherung`,
`.alt`, `.vorher`, die alten deutschen Namen, `fortschritt.json` und das alles in
`alt-<Zahl>`-Ordnern. Nur bekannte Namen: Eigene Dateien des Spielers bleiben, ein
Ordner geht nur, wenn er danach leer ist, Verknüpfungen wird nicht gefolgt.
Spielstände bleiben. Danach beginnt Kapitel 1 mit neuem Flug, ohne Programmstart.
Im normalen Spiel beginnt nur der Flug von vorn, Dateien bleiben unberührt.
Das Argument `neu` verschiebt weiter nur.

## Einstellungen
`einstellungen.json` (gitignored, `FLIPBURN_EINSTELLUNGEN`), sofort wirksam, für
alle Stände: Vollbild, VSync, Schatten (aus/an), Kantenglättung (aus/2x/4x),
Größe der Anzeigen (80 bis 140 %), Schriftgröße im Terminal (80 bis 160 %),
Mausempfindlichkeit (50 bis 200 %), Leistungsanzeige. Die Vorgaben sehen aus wie
bisher. Bei Bildern und Messungen (`FLIPBURN_SCREENSHOT`) gelten die Vorgaben, wenn
kein `FLIPBURN_EINSTELLUNGEN` gesetzt ist. Unlesbares fällt auf die Vorgabe zurück,
Zahlen werden begrenzt.

## Verworfen
Nur Code und Fortschritt speichern (Flug nach dem Laden weg); beliebig viele
benannte Stände (mehr Bedienung, später möglich); Ordner je Stand (nicht in einem
Zug schreibbar).

## Schnittstellen
```rust
// sim: Vessel samt Core, Route und Uhr verlustfrei aus- und einlesen,
// ohne Abhängigkeiten. Bahn (Track) aus dem Plan neu rechnen.
// mission::save
impl Voyage {
    pub fn to_json(&self) -> Option<serde_json::Value>;      // None nach Absturz
    pub fn from_json(v: &serde_json::Value) -> Result<Voyage, String>;
}
// mission::settings
pub struct Settings { pub fullscreen: bool, pub vsync: bool, pub shadows: bool,
    pub antialiasing: u8, pub ui_scale: u16, pub code_scale: u16, pub mouse: u16,
    pub performance: bool }
impl Settings { pub fn load(&Path) -> Self; pub fn save(&self, &Path) -> io::Result<()>; }
// bord::saves
pub enum Mode { Outage, Free }
pub enum Slot { Auto, Number(u8) }            // 1 bis 5
pub struct Learning { progress, charge: f64, active: System, programs: Vec<ProgramText> }
pub struct ProgramText { system, file: Option<String>, unsaved: Option<Unsaved> }
pub struct SaveGame { saved_at: u64, flight: Option<Value>, view: Value, learning: Option<Learning> }
pub enum SlotState { Empty, Unreadable(String), Used(SaveGame) }
pub fn read_slot(folder, Mode, Slot) -> SlotState;
pub fn write_slot(folder, Mode, Slot, &SaveGame) -> io::Result<()>;
pub fn delete_slot(folder, Mode, Slot) -> io::Result<()>;
pub fn collect_programs(folder: &Path, documents) -> Vec<ProgramText>;
pub fn restore_programs(folder: &Path, &Learning) -> io::Result<()>; // Dateien, .sicherung, Fortschritt
pub fn is_untouched(&Learning) -> bool;
pub fn age(saved_at: u64, now: u64) -> String;
pub fn erase(folder: &Path) -> io::Result<()>;
```

## Aufteilung
1. `sim` und `mission::save`. 2. `bord::saves` und `mission::settings`.
3. `game`: Menü, Anschluss, Einstellungen anwenden.
