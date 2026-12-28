# Schiffsmodell Kestrel: Umsetzungsplan

> Ausführung mit superpowers:subagent-driven-development. Sonnet baut, die
> Hauptsession (Opus) prüft jede Aufgabe. Keine Commits ohne Wort des Nutzers.

**Ziel:** Ein detailliertes, eigenständiges Schiffsmodell als `.glb`, erzeugt
durch ein Blender-Skript, danach eingebaut in die Schiffsansicht.

**Aufbau:** `tools/ship/` erzeugt das Modell ohne Oberfläche mit Blender 5.3.
Der MCP-Server zeigt das Ergebnis im offenen Blender; Korrekturen gehen immer
ins Skript zurück. `game` lädt nur die fertige `.glb`.

**Entwurf:** `docs/superpowers/specs/2026-12-28-schiffsmodell-design.md`

## Feste Vorgaben
- Eigener Entwurf: keine Formen, Namen, Zeichen oder Farbschemata aus Vorlagen.
- 1 Einheit = 1 m, Nase +X, x genau von -50 bis +50, Schwerpunktachse = X-Achse.
- Düsenmund x = -50, Radius 7,5; innen offen, damit der Strahl bei x = -49 passt.
- Jede Ecke näher als 58 m am Ursprung (Kamera kommt bis 60 m heran).
- 100.000 bis 200.000 Dreiecke, höchstens 8 Materialien, Texturen bis 4096.
- Fester Zufallsstartwert: Zwei Läufe liefern dieselbe Geometrie.
- Nur selbst erzeugte Texturen. Kommentare auf Deutsch.

## Worauf die Prüfung achtet
- Umgedrehte Normalen (im Spiel als Löcher sichtbar): `check.py`.
- Nicht verbundene, schwebende Teile: Sichtprüfung in Nahaufnahmen.
- Flimmernde, deckungsgleiche Flächen: Sichtprüfung, Abstand mindestens 2 cm.
- Erkennbarkeit aus 60 m, 200 m und 2 km Abstand.
- Schattenseite nicht völlig schwarz.

## Aufgabe 1: Geometrie
Dateien: `tools/ship/kestrel.py` (baut die Szene), `tools/ship/check.py`
(misst), `tools/ship/render.py` (Bilder).

Schnittstellen:
- `kestrel.build(seed: int = 7) -> bpy.types.Collection`, Sammlung `Kestrel`.
  Ersetzt nur eine gleichnamige eigene Sammlung, rührt sonst nichts an.
- Aufruf: `blender -b --factory-startup -P tools/ship/<datei>.py -- <args>`
- `check.py` endet mit Code 1, wenn eine der festen Vorgaben verletzt ist.
- `render.py -- --out DIR --size WxH --samples N --views a,b,c`
  mit den Ansichten `hero`, `side`, `front`, `rear`, `hull`, `tanks`, `far`.

- [x] `check.py` zuerst, gegen eine leere Sammlung muss es scheitern
- [x] Baugruppen bauen, bis `check.py` besteht
- [x] Ansichten rendern, selbst ansehen, nachbessern
- [x] Im offenen Blender über MCP zeigen

## Aufgabe 2: Oberflächen und Export
Dateien: `tools/ship/surface.py`, `tools/ship/export.py`, Ergebnis
`crates/game/assets/kestrel.glb`.

- [x] Materialien: Lack (gebrochenes Weiß, Anthrazit, Ocker), Metall, Tank,
      Radiator, Düse mit Anlauffarben, Fenster (leuchtend)
- [x] Plattenfugen, Lackabrieb an Kanten, Schmutz, Hitzespuren
- [x] UV-Atlas und Backen: Farbe, Normalen, Rauheit/Metall, AO, Leuchten
- [x] Export, Wiedereinlesen in leeres Blender, `check.py` auch dagegen
- [x] Bilder aus der wieder eingelesenen `.glb`, nicht aus der Quellszene

**Halt:** Abnahme der Bilder durch den Nutzer.

## Aufgabe 3: Einbau ins Spiel
Dateien: `crates/game/src/ship_view.rs`, `crates/game/Cargo.toml` nach Bedarf,
`crates/mission/src/model.rs`, `README.md`.

- [x] `.glb` unter `ShipRoot` laden, unabhängig vom Arbeitsverzeichnis
- [x] `ship_parts()` samt Tests entfernen, `TAIL_X` und `NOSE_X` für den Strahl
      behalten; Test: Maße der `.glb` passen zu diesen Konstanten
- [x] Spiegelumgebung, damit Metall nicht schwarz wirkt
- [x] Tests, Clippy über den ganzen Workspace, Screenshots aus dem Spiel
