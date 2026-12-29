# Hafen 1 in der Erdumlaufbahn

Auftrag des Nutzers vom 29.12.2026: „lege mit Hafen 1 los“, als erster Schritt
vor dem Andockmodus. Ziel: Die Station steht im Spiel, sieht aus der Nähe gut aus
und liegt an einer berechenbaren Stelle, an die man später andocken kann.

## Nicht in diesem Schritt
Andockmodus, Festmachen, Zusammenstoß mit der Station (man fliegt hindurch),
Depot 2 und Werft 3 im Spiel.

## Bahn (`sim::station`)
- Wege: (A, gewählt) feste Kreisbahn um die Erde als Funktion der Zeit;
  (B) mitintegrieren wie das Schiff. A ist zu jeder Zeit sofort bekannt, hängt nie
  von Bildrate oder Zeitraffer ab und braucht nichts im Spielstand. Preis: Ein
  antriebsloses Schiff driftet langsam gegen die Station (Gezeiten von Sonne und
  Mond). Diese Drift wird gemessen und hier eingetragen.
- Gemessen (`sim/tests/station.rs`, Start mit gleichem Ort und Tempo wie die
  Station), Abweichung nach 10 min / 60 min: 10.09.2035: 0,34 m / 13,0 m;
  17.09.2035: 1,28 m / 47,5 m; 01.03.2036: 0,83 m / 28,8 m; 21.06.2044:
  1,60 m / 56,1 m. Relativtempo dabei höchstens 0,006 m/s / 0,031 m/s.
- Radius `START_RADIUS` wie der Start des Schiffs. Die Phase folgt aus dem
  Flugstart: Zu Beginn steht die Station gut 1 km neben dem Schiff, beleuchtet
  im ersten Bild und nie in der Flugrichtung (`mission::station::start_offset`),
  bei fast gleicher Geschwindigkeit (Unterschied unter 0,15 m/s). Zuerst lag sie
  800 m hinter und 600 m südlich des Schiffs: außerhalb des ersten Bilds. Startzustand und Pläne des Schiffs bleiben
  unverändert. Jeder Flug beginnt so bei Hafen 1.
- Umlauf mit wirklich drehendem Radiusvektor. `Target::state` tut das nicht und
  ist hier unbrauchbar.
- Nach Neuplanung und nach dem Laden eines Spielstands steht die Station an
  derselben Stelle wie ohne. Alte Stände laden weiter.
- Lage: Ringachse (Modell +X) nach Norden der Ekliptik, Solarflügel (Modell +Z)
  zur Sonne. Der Ring dreht sich mit 2 U/min, sein Winkel ist eine Funktion der
  Zeit. Bei hohem Zeitraffer darf er im Bild nicht flimmern.
- Andockplätze: Ort, Anflugachse und Richtung der Schiffsnase als Konstanten in
  `mission`, ein Test vergleicht sie mit dem Modell (wie `kestrel_glb.rs`).

## Modell (`crates/game/assets/hafen1.glb`, Git LFS)
- `tools/station/export.py`: Ursprung im Schwerpunkt, Meter, Achsen wie die
  Kestrel (+Y oben im glTF). Knoten `hub.ring` und `hub.dock_1..4` bleiben
  eigene Knoten.
- Oberflächen: wenige gemeinsame, kachelnde Texturen (Platten, Fugen, Schrauben,
  Gebrauchsspuren; Farbe, Normalen, ORM) über Würfelprojektion statt eines
  gebackenen Atlas. So bleiben Flächen aus 60 m scharf, und alle Stationen teilen
  sich die Dateien. Umgebungsverdeckung als Eckenfarbe.
- Große, lesbare Aufschrift und Platznummern an den Andockplätzen, Flutlicht
  auf den Andockringen.
- Höchstens 40 MB und 300.000 Dreiecke.

## Spiel
- Schiffsansicht: Station relativ zum Schiff, alles bis zur Grafik in `f64`.
  Fern über `scene::apparent`, damit die Erde sie richtig verdeckt. Unter einem
  Bildpunkt ausgeblendet. Schatten auf der Station selbst, solange sie nah ist.
- Marke mit Name und Abstand in der Schiffsansicht; in der Karte Punkt, Name und
  Umlaufbahn, wenn man nah genug an der Erde ist, und im Infofeld nach Anklicken
  Abstand und relatives Tempo. Im Lernmodus Werte erst mit Scanner, wie bei den
  Planeten.
- Fehlt die Modelldatei, läuft das Spiel ohne Stationsmodell weiter.
- Alle Texte Deutsch und Englisch.

## Prüfen
- Tests: Lage beim Start, Umlaufzeit (Kepler), unabhängig von Bildrate und
  Zeitraffer, Spielstand, Neuplanung, Andockplätze gegen das Modell.
- Drift eines antriebslosen Schiffs nach 10 min und 1 h.
- Bilder: Start, nah am Andockplatz, Ring, Nachtseite, Karte.
- Bildzeit und Speicher vorher und nachher, je dreimal im Wechsel.
