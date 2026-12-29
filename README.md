# flipburn (Arbeitstitel)

Weltraumsimulation im Sonnensystem mit realistischer Orbitalmechanik und
starken Dauerschub-Antrieben.

```sh
cargo test -p lang -p sim -p mission -p cli -p bord  # ohne Bevy-Build
cargo run --release -p cli
cargo run --release -p cli -- --g 0.3 --date 2036-04-01 --csv bahn.csv
cargo run --release -p game                  # Spiel (Bevy, Rust ab 1.95)
cargo run -p game --features dev             # schnellere Neubauten
```

| Pfad | Inhalt |
|---|---|
| `crates/lang` | Sprache der Oberfläche (Deutsch oder Englisch) und zweisprachige Texte |
| `crates/sim` | Physik ohne Engine und ohne Abhängigkeiten: Ephemeriden, Gravitation, Integratoren, Antrieb, Autopilot |
| `crates/mission` | Flüge, 3D-Karte (`map`), Anzeigetexte; ohne Engine, getestet |
| `crates/bord` | Prototyp: Programme des Spielers übersetzen, abgeschottet ausführen, Aufgaben |
| `crates/cli` | Konsolen-Demo Erde–Mars |
| `crates/game` | Schiffsansicht und Karte mit Bevy, dünne Schicht über `mission` |
| `PLAN.md` | nächste Schritte |

Die Schrift Fira Mono in `crates/game/fonts` steht unter der SIL Open Font
License (`OFL.txt`).

## Schiffsmodell

Das Schiff liegt fertig in `crates/game/assets/kestrel.glb` und wird nicht in
die Programmdatei eingebettet. Unter cargo findet das Spiel den Ordner von
selbst; wer die fertige Programmdatei weitergibt, legt `assets` daneben (oder
setzt `BEVY_ASSET_ROOT` auf den Ordner, der `assets` enthält). Fehlt die Datei,
läuft das Spiel mit einer Meldung ohne Schiff weiter.

Neu erzeugt wird sie mit Blender 5.3 aus den Skripten in `tools/ship`:

```sh
blender -b --factory-startup -P tools/ship/export.py     # baut, backt, exportiert
blender -b --factory-startup -P tools/ship/check.py -- --glb crates/game/assets/kestrel.glb
blender -b --factory-startup -P tools/ship/render.py -- --out bilder --glb crates/game/assets/kestrel.glb
cargo test -p mission --test kestrel_glb                 # Maße passen zum Spiel
```

Ein Bild aus dem laufenden Spiel, danach beendet es sich (weitere Angaben in
`crates/game/src/screenshot.rs`):

```sh
FLIPBURN_SCREENSHOT=$PWD/bild.png FLIPBURN_ABSTAND=150 FLIPBURN_SCHUB=1 cargo run --release -p game
```

## Raumstationen

Drei Stationen aus einem Baukasten in `tools/station`: `parts.py` (Teile mit
genormten Anschlüssen), `stations.py` (Baulisten, eine neue Station ist ein
neuer Eintrag), `check.py` (Anschlüsse, Durchdringungen, Dreiecke, Sonne,
Andocken mit der echten `kestrel.glb`, drehender Ring, dazu die fertige
`hafen1.glb`). Depot 2 und Werft 3 gibt es nur in Blender.

```sh
blender -b --factory-startup -P tools/station/export.py              # hafen1.glb, etwa 30 s
blender -b --factory-startup -P tools/station/check.py               # ein paar Minuten
blender -b --factory-startup -P tools/station/check.py -- --selftest # Gegenproben
blender -b --factory-startup -P tools/station/shots.py -- --out bilder   # Bilder der .glb
blender -b --factory-startup -P tools/station/build.py -- --save stationen.blend
blender -b --factory-startup -P tools/station/render.py -- --out bilder  # alle Stationen
```

`export.py` schreibt `crates/game/assets/hafen1.glb` (Git LFS) selbst
(`glb.py`), gleiche Quellen ergeben die gleiche Datei. Ursprung ist der
Schwerpunkt bei einheitlicher Flächendichte, Achsen wie bei der Kestrel. Knoten:
`hub.ring` (dreht um X) und `hub.dock_1` bis `hub.dock_4` (X = Anflugachse,
+Y im glTF = Schiffsnase). Die Oberflächen (`textures.py`, `surfaces.py`) sind
drei kachelnde Sätze in Würfelprojektion, die Umgebungsverdeckung liegt in den
Eckenfarben. Ändert sich die Geometrie, verschieben sich Schwerpunkt, Docks,
Ring und Hüllradius: dann auch `mission::station` anpassen
(`--docks datei.json` gibt die Zahlen aus).

## Planeten

Planetenkarten: [Solar System Scope](https://www.solarsystemscope.com/textures/),
CC BY 4.0, bearbeitet (Einzelheiten in
`crates/game/assets/planets/LIZENZ.md`). Wie das Schiffsmodell liegen sie im
Ordner `assets` und werden nicht in die Programmdatei eingebettet. Eine Karte
lädt erst, wenn ihr Körper mehr als 8 Pixel Radius hat; bis dahin und bei
fehlender Datei bleibt er einfarbig, mit richtiger Phase. Die Drehlage folgt
den IAU-Angaben (`sim::rotation`).

Die Atmosphären sind Einfachstreuung (Rayleigh und Dunst) entlang des
Sehstrahls mit Ozonschicht bei der Erde, gemeinsam für Scheibe und Saum
(`planet.wgsl`, Referenz und Tests in `mission::air`, Werte je Körper in
`mission::globe`). Skalenhöhen sind zur Sichtbarkeit überhöht; Mehrfachstreuung ist nur grob ersetzt.

Zum Prüfen lässt sich ein Bild nahe einem Körper aufnehmen:

```sh
FLIPBURN_SCREENSHOT=$PWD/bild.png FLIPBURN_ORT=saturn FLIPBURN_RADIEN=6 FLIPBURN_OHNE=schiff,text cargo run --release -p game
```

## Licht

Die Sonne ist praktisch die einzige Lampe, die Schattenseite ist fast schwarz.
Nahe Körper beleuchten das Schiff in ihrer Farbe (Stärke aus Größe, Abstand,
Albedo und Phase, `mission::light`), bei Schub beleuchtet der Abgasstrahl Düse
und Schildrücken. Alles davor ist durch den Schild abgeschattet. Planeten,
Sterne und Himmel trifft keines dieser Lichter. Kein Raytracing.

## Ansichten

Hauptansicht ist die **Außenansicht des Schiffs**: Das Schiff steht in der
Mitte, die Kamera umkreist es im Inertialsystem (Norden der Ekliptik oben). Eine
Ansicht aus dem Cockpit ist für später vorgesehen. Marken zeigen prograd und
retrograd (relativ zum Körper, in dessen Einflusssphäre das Schiff ist) und das
Ziel; außerhalb des Bildes stehen sie am Rand auf der Seite, zu der man drehen
muss. Ferne Körper werden herangeholt, ohne dass sich ihr Bild ändert, und haben
mindestens 1 Pixel Radius.

Der Himmel zeigt die Milchstraße an ihrer wahren Stelle (galaktischer Pol
J2000), heller zum Zentrum im Schützen, mit Staubwolken, dazu vier kleine
Farbnebel und zum Band hin dichtere Sterne. Sterne, Staub und Nebel sind
erfunden. Er wird beim Start im Hintergrund gerechnet (auf dem M5 Pro knapp
2 s, bis dahin schwarz) und spiegelt sich im Schiff. Zum Prüfen:
`FLIPBURN_HIMMEL=zentrum|gegen|nebel1`, `FLIPBURN_ANSICHT=karte`,
`FLIPBURN_HILFE=1`, `FLIPBURN_BLICK=standard`, für Flugzustand und
Fenstergröße `FLIPBURN_AUSRICHTEN=5..9`, `FLIPBURN_ORBIT`, `FLIPBURN_VOR`,
`FLIPBURN_AUS` und `FLIPBURN_FENSTER=BxH` (`game/src/scenario.rs`).

Das **HUD** der Schiffsansicht hat unten die Kurslinse: eine Scheibe mit der
Nase in der Mitte, der Abstand einer Marke ist ihr Winkel zur Nase (Rand:
genau hinten). Die Bögen zeigen Triebwerk (links, mit Kerbe für den Regler)
und Delta-v (rechts). Daneben stehen Tempo, Schub und Ausrichtwinkel bzw.
Höhe, Delta-v und Bahn, darunter die fünf Ausrichthilfen, auch mit der Maus
anklickbar. Oben links Datum und Modus, oben rechts das Ziel, Meldungen über
der Linse. Gezeichnet in `game/src/instruments.rs`, aufgeteilt in
`mission::layout`.

Die **Karte** ist die zweite Ansicht, eine 3D-Karte mit Raster in der
Ekliptik (beschriftete Entfernungsringe) und den Körpern aus der
Schiffsansicht. Sie zeigt die Route mit Schub, Wende und Bremsen samt Datum,
den Zielort bei Ankunft, die eigene Umlaufbahn mit tiefstem und höchstem Punkt
und auf Kollisionskurs den Aufschlag. Ein Klick auf Körper oder Namen setzt den
Fokus und öffnet Entfernung, Tempo und Funklaufzeit; im freien Spiel wählt man
dort auch das Ziel des nächsten Flugs (wie Z, Enter plant). Im Lernmodus fehlen
Route und Werte, solange sie nicht freigeschaltet sind. Kamera und Zeichnen
rechnet `mission::map` in `f64`, `game/src/map.rs` zeichnet nur.
Flugziele sind Mars, Venus, Merkur und Jupiter. Die Flugtasten wirken in beiden
Ansichten gleich.

**Hafen 1** kreist auf der Starthöhe um die Erde; zu Beginn jedes Flugs steht
er gut 1 km neben dem Schiff, abseits der Flugrichtung. Die Bahn ist fest
(`sim::station`), ein antriebsloses Schiff driftet daher langsam dagegen (in
10 Minuten höchstens wenige Meter). Die Schiffsansicht zeigt Modell und Marke
mit Abstand, die Karte nahe der Erde Punkt, Name und Umlaufbahn; ein Klick
öffnet Abstand und relatives Tempo, im Lernmodus erst mit Scanner. Andocken und
Zusammenstoß gibt es noch nicht, man fliegt hindurch. Zum Prüfen setzt
`FLIPBURN_HAFEN=x,y,z` das Schiff fürs Bild an diesen Ort im Stationssystem
(Meter, x Ringachse, z zur Sonne).

Die **Leistungsanzeige** (oben rechts) zeigt Bilder je Sekunde (letzte
Sekunde), das Mittel der langsamsten 1 % aus 8 s, Pixelzahl und Grafikkarte.
Mit Vsync deckelt der Bildschirm die FPS; die Reserve zeigt erst Shift+3.
GPU-Zeit, CPU-Last und Arbeitsspeicher fehlen, weil Bevy sie auf dem Mac nicht
misst.

| Taste | Wirkung |
|---|---|
| Leertaste | Pause |
| Hoch / Runter | Zeitraffer 1x bis 100.000x |
| 1 / 2 / T | Schiffsansicht / Karte / wechseln |
| Esc | Pausenmenü auf / zu (bei offenem Terminal: erst das Terminal zu) |
| 0 (oder F1) | Hilfe auf / zu (Reiter: Links/Rechts, Tab oder Klick; Esc schließt) |
| 3 (oder F3) | Leistungsanzeige an / aus |
| Shift+3 (bei offener Anzeige) | Vsync aus / an |
| Mausrad | Zoom |
| Links ziehen | Kamera drehen (Karte: auch kippen) |
| Klick (Karte) | Körper, Schiff oder Hafen 1 wählen |
| Tab / Shift+Tab | Fokus der Karte wechseln |
| G / F | Schub in Schritten von 0,05 g (0,05 bis 1 g) |
| Rechts / Links | Startdatum um 1 Tag, mit Shift um 30 |
| Z | nächstes Ziel (Y wirkt ebenso, wegen QWERTZ und QWERTY) |
| Enter | neu planen und starten |
| R | denselben Flug von vorn, mit vollem Tank und Autopilot |
| M | Handsteuerung an / aus (aus: antriebslos) |
| P | Autopilot; passt der Plan nicht mehr, wird neu geplant |
| N | antriebslos |
| Komma | nur `systemausfall`: Triebwerksprogramm zünden / abbrechen |
| 4 | in den Orbit einschwenken und ihn halten |
| 5 / 6 | Nase nach prograd / retrograd ausrichten und halten |
| 7 / Shift+7 | zum Ziel / vom Ziel weg |
| 8 / Shift+8 | normal / antinormal |
| 9 / Shift+9 | radial nach außen / innen |
| A / D | Gieren links / rechts |
| W / S | Nase runter / hoch |
| Q / E | Rollen links / rechts |
| H | Drehung abbremsen an / aus (Vorgabe an) |
| V / C | Schub mehr / weniger (ganzer Weg in 2 s) |
| B / X | voller Schub / Schub aus |
| I / K | Steuerdüsen vor / zurück |
| J / L | Steuerdüsen links / rechts |
| U / O | Steuerdüsen hoch / runter |

## Hilfe

0 oder F1 (oder „Hilfe“ im Pausenmenü) öffnet eine eigene Seite mit den
Reitern Erste Schritte, Fliegen, Ausrichten, Karte, Flug planen und im
Lernmodus Bordterminal; zuerst offen ist der zur Lage passende. Solange sie
offen ist, ruht der Flug. Im Lernmodus sind gesperrte Tasten gedämpft und nennen
das fehlende System. Inhalt und Aufteilung stehen in `mission::help`,
gezeichnet in `game/src/menu/help.rs`; ein Test vergleicht die genannten Tasten
mit denen in den Quelltexten des Spiels. Fürs Bild: `FLIPBURN_HILFE=1..6`.

## Pausenmenü, Spielstände, Einstellungen

Esc (oder ein Klick auf „Esc: Menü“ oben links) öffnet das Menü: Weiter,
Speichern, Laden, Einstellungen, Hilfe, Kompletter Neustart, Beenden. Bedienung mit
Maus oder Pfeiltasten, Enter, Esc (zurück) und Entf (Stand löschen). Solange es
offen ist, steht alles still.

Je Modus gibt es fünf Plätze und „Automatisch“, eine JSON-Datei je Stand in
`spielstaende/` (`FLIPBURN_SPIELSTAENDE` ersetzt den Ordner). Ein Stand enthält
den Flug bitgenau und die Ansicht, im Lernmodus auch Fortschritt, Batterie und
alle Programme samt ungespeichertem Text. Nach „Automatisch“ geht der jetzige
Stand vor jedem Laden und beim Beenden (Menü, Fenster schließen, Cmd+Q); im
normalen Spiel erst nach einer Minute Flug oder einer Änderung, ein unberührter
Lernmodus nie. „Kompletter Neustart“ löscht Programme und Fortschritt, die
Spielstände bleiben.

Die Einstellungen (Sprache, Vollbild, VSync, Schatten, Kantenglättung, Größe der
Anzeigen, Schrift im Terminal, Mausempfindlichkeit, Leistungsanzeige) wirken
sofort und stehen in `einstellungen.json` (`FLIPBURN_EINSTELLUNGEN`). In kleinen
Fenstern wird nur so weit vergrößert, wie alles hineinpasst. Fürs Bild:
`FLIPBURN_MENUE=haupt|speichern|laden|einstellungen|neustart`.

## Sprache

Oberfläche und Lernmodus gibt es auf Deutsch und Englisch. Umgeschaltet wird in
den Einstellungen, erste Zeile „Sprache / Language“; das wirkt sofort.
`FLIPBURN_SPRACHE=de|en` geht beim Start vor und wird erst gespeichert, wenn
man die Sprache selbst umstellt. Unberührte Vorlagen im Lernmodus wechseln mit,
eigener Code bleibt unverändert. Der Programmcode ist immer englisch. Bereits
gegebene Antworten des Bordcomputers bleiben in der alten Sprache. Konsole und
`cli` sind deutsch.

## Probelauf

`FLIPBURN_SPIEL` spielt im laufenden Spiel mit Fenster Eingaben ab und macht
Bilder, etwa `FLIPBURN_SPIEL="Escape;bild:menue;ArrowDown;Enter;warte:2;ende"`.
Die Bilder landen in `FLIPBURN_SPIEL_BILDER`, alle Schritte stehen in
`crates/game/src/play.rs`. Programme, Spielstände und Einstellungen dabei auf
eigene Ordner setzen (`FLIPBURN_PROGRAMME`, `FLIPBURN_SPIELSTAENDE`,
`FLIPBURN_EINSTELLUNGEN`).

## Ausrichthilfen

Die Tasten 5 bis 9 drehen die Nase in die Richtung und halten sie, auch wenn
sie wandert; nochmal dieselbe Taste oder Drehen von Hand schaltet ab. Schub und
Steuerdüsen bleiben beim Spieler. Aus dem antriebslosen Flug wird dabei auf
Handsteuerung geschaltet, Autopilot und Orbit werden nicht verlassen.
Prograd, normal und radial gelten relativ zu dem Körper, in dessen
Einflusssphäre das Schiff beim Einschalten war; radial zeigt senkrecht von ihm
weg. Die Richtungen rechnet `sim::aim`, ihre Lage in der Kurslinse
`mission::lens`.

## Systemausfall: Bordsysteme in Rust schreiben (Prototyp)

    rustup target add wasm32-unknown-unknown     # einmalig
    cargo run --release -p game -- systemausfall
    cargo run --release -p game -- systemausfall neu   # von vorn, zum Vorführen

Die Bordsysteme sind ausgefallen und werden Kapitel für Kapitel in Rust neu
geschrieben, je drei Aufgaben mit drei Tipps:

| Kapitel | Datei in `programme/` | Funktionen | gibt frei |
|---|---|---|---|
| 1 Notstrom | `emergency_power.rs` | `main_switch`, `time_left`, `warning` | Licht, Anzeigen, Batterie |
| 2 Handsteuerung | `manual_control.rs` | `turn`, `hold`, `throttle` | A D (dein Code), dann W S Q E, I J K L U O und H, dann V C B |
| 3 Lageregelung | `attitude.rs` | `align`, `shortest_way` | Ausrichthilfen 5 bis 9 |
| 4 Triebwerk | `engine.rs` | `thrust`, `mean` | Komma: Triebwerksprogramm |
| 5 Scanner | `scanner.rs` | `count`, `nearby`, `nearest` | Himmelskörper auf der Tafel |

Programmcode ist englisch, auch die Variablen; Oberfläche und Erklärungen gibt es
auf Deutsch und Englisch. In Kapitel 3 und 4 ist die zweite Aufgabe eine Fehlersuche:
`shortest_way` bzw. `mean` stehen mit zwei falschen Stellen in der Vorlage. Das
Schiff rechnet `s.angle` und `e.temperature` mit diesen Funktionen aus, ein
Fehler wirkt also im Flug. Geprüft wird an festen Werten. Kapitel 5 übt Listen,
`for` und `Option`; der Scanner sieht etwa einmal je Sekunde neu nach (Abstand
zur Oberfläche in Mio. km, `mission::scan`).

Dateien mit den früheren deutschen Namen stellt das Spiel beim Start einmalig um
(`bord::migration`): Es entsteht die englische Datei, die alte bleibt als
`<alter Name>.vorher` erhalten. Umbenannt werden nur die bekannten Namen, eigene
Variablen bleiben. Fehlt dabei `shortest_way` oder `mean`, wird die Funktion
unten angehängt und Aufgabe 2 dieses Kapitels ist wieder offen.

In Kapitel 4 zündet **Komma** (oder der Knopf „Zünden“ rechts neben der
Ausrichtleiste) das Programm; nochmal Komma oder X bricht ab, V, C und B
übernehmen von Hand. Das Schiff fragt `thrust` achtmal je Sekunde Flugzeit, die
Nase bleibt, wo sie ist (die Ausrichthilfen dürfen weiterlaufen). Das Programm
endet, wenn das Ziel erreicht ist und es 3 s lang 0.0 liefert. `e.speed` ist
das seit der Zündung aus dem Schub gewonnene Tempo. Das Triebwerk heizt sich
dabei auf (`mission::burn`): Vollschub aus dem Kalten reicht knapp 25 s, dann
schaltet der Schutz bei 1000 °C ab, neu gezündet wird erst unter 600 °C. Die
Temperatur gibt es nur für das Programm; Schub von Hand heizt nicht, und im
normalen Spiel tut Komma nichts. Ablauf und Orbit (Kapitel 6) fehlen noch.

Gesperrte Tasten melden, welches System fehlt. X (Schub aus) geht immer,
Autopilot (P) und Orbit (4) bleiben aus. Eine offene Aufgabe gibt ihre Taste
schon zum Ausprobieren frei.

Geschrieben wird direkt im Spiel: Punkt öffnet das Bordterminal, Esc schließt
es. Cmd+S (Windows und Linux: Strg+S) speichert, das Spiel übersetzt und lädt
sofort. Reiter im Terminal wechseln zwischen den freigeschalteten Dateien;
geschaffte Systeme laufen weiter und lassen sich weiter ändern. Solange das
Terminal offen ist, gehen alle Tasten an den Text. „Extern öffnen“ nimmt
stattdessen den Texteditor des Systems. 3 deckt einen Tipp auf (im Terminal:
Knopf „Tipp“).

Rechts neben dem Terminal beantwortet der Bordcomputer Fragen: Er nennt die
Bausteine der offenen Aufgabe, erklärt sie an Beispielen und erklärt Fehler,
die Lösung verrät er nicht. Ist eine Aufgabe geschafft, zeigt er einen Kniff, mit
dem sie kürzer oder klarer geht („Geht es kürzer?“ holt ihn wieder). Cmd+E (Windows und Linux: Strg+E) oder ein Klick
wechselt zwischen Code und Frage, Enter fragt, Esc geht zurück zum Code.
Mausrad und Hoch/Runter rollen den Verlauf. In kleinen Fenstern liegt das
Gespräch über dem Code und wird mit „Fragen“ bzw. „Zum Code“ umgeschaltet. Zum
Ansehen: `FLIPBURN_FRAGE` (`game/src/terminal.rs`).

Der Fortschritt steht in `programme/fortschritt.json`; fehlt die Datei, beginnt
es von vorn, der eigene Code bleibt. Ungespeicherter Text liegt als
`<Datei>.sicherung` daneben und kommt beim nächsten Start zurück. `neu`
verschiebt alles nach `programme/alt-<Zeit>` und löscht nichts. Zum Ansehen
eines Kapitels: `FLIPBURN_KAPITEL=2` (speichert den gewählten Stand nicht; alte Dateien werden trotzdem umgestellt). Editor,
Übersetzen, Ausführen und Aufgaben stehen in `crates/bord`.

## Orbit und Absturz

Neben der Kurslinse (Karte: im Feld „Bahn“) stehen Höhe, Umlaufzeit sowie
tiefster und höchster Bahnpunkt um den Körper, in dessen Einflusssphäre das
Schiff ist. Führt die Bahn in einen Körper, wird gewarnt und der Zeitraffer
gebremst, so dass bis zum Aufschlag mindestens 10 s Echtzeit bleiben. Jede
Berührung des mittleren Radius zerstört das Schiff: Es glüht auf und explodiert
(`mission::blast`). R oder Enter beginnen neu.

Taste 4 schwenkt in eine Kreisbahn in der jetzigen Bahnebene ein, mindestens
2 % des Körperradius (nie unter 30 km) hoch, und hält sie. Um die Sonne geht
das nicht. Reicht der Schub nicht, sagt das eine Vorabrechnung sofort. P plant
danach den Flug zum Ziel neu.

Die Tasten meinen die Position auf einer US-Tastatur. Drehen und Schieben
beziehen sich auf das Schiff: Liegt es in der Ekliptik mit der Oberseite nach
Norden, dreht A auf der Karte gegen den Uhrzeiger.

Das Schiff dreht mit 2 °/s² und höchstens 10 °/s, eine Wende um 180° dauert
23 s. Die Steuerdüsen schieben von Hand mit 0,5 m/s², im Autopiloten mit
0,05 m/s². Drehen kostet keinen Treibstoff. Wo die Düsen sitzen und welche
zünden, rechnet `mission::thrusters`.

Schub, Datum und Ziel des nächsten Flugs gelten erst nach Enter. Scheitert die
Planung, bleibt der alte Flug. Während einer Neuplanung mit P steht die Zeit,
bei einem neuen Flug läuft der alte weiter. Von Hand ist der Zeitraffer auf 100x
begrenzt. Nach der Ankunft hält das Schiff die Zielbahn; die Uhr läuft bis 2050.

## Regeln für `sim`

- Nur SI-Einheiten und `f64`, heliozentrisch, Ekliptik J2000.
- Keine Abhängigkeit zu Bevy. Die Engine liest nur Zustände aus.
- Zeit nie mit beliebigen kleinen Schritten aufsummieren. `f64`-Sekunden lösen
  heute nur 0,24 µs auf, bei 400 km/s wird daraus über Tage ein Fehler von
  Kilometern. Die Integratoren runden den Schritt passend; als Spieltakt 1/64 s
  statt 1/60 s nehmen, denn das ist exakt darstellbar.

## Bekannte Grenzen

- Planetenbahnen gelten von 1800 bis 2050, der Mond ist grob genähert.
- Der Autopilot fand bei 0,15 g und 0,3 g für alle 261 geprüften Startdaten
  (alle 3 Tage, 2035 bis 2037) eine Bahn, bei 0,1 g für 255. Darunter scheitert
  er häufiger. Oberflächen müssen den Fehlerfall anzeigen.
- Er weicht keinem Körper aus. Demo und Karte warnen bei zu geringem Abstand,
  ein Aufschlag zerstört das Schiff.
  Manche Bahnen führen bis auf 0,034 AE an die Sonne.
- Bei 0,05 g scheitert die Planung öfter und kann einige Sekunden dauern. Die
  Karte plant im Hintergrund, das Bild bleibt dabei nicht stehen.
