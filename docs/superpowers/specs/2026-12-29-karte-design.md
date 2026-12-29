# Karte in 3D

Vom Nutzer am 29.12.2026 freigegeben („die ist noch zu basic“, Weg B).

## Absicht
Die Karte soll zeigen, wo man ist, wohin man fliegt und was als Nächstes
geschieht, und so gut aussehen wie die Schiffsansicht. Heute: Kreise auf
Schwarz, ein Textblock über den Bahnen, nichts anklickbar.

## Wege
- A: 2D aufhübschen. Schnell, bleibt flach.
- **B (gewählt): echte 3D-Karte.** Drehen, kippen, stufenlos zoomen vom ganzen
  System bis zur Umlaufbahn um einen Planeten.
- C: Hologramm-Tisch. Technisch wie B; erst mit dem Cockpit.

## Inhalt
- **Kamera:** Fokus auf Sonne, Körper oder Schiff; Ziehen dreht und kippt,
  Mausrad zoomt, Tab wechselt den Fokus wie bisher, mit weicher Fahrt. Beim
  Öffnen schräg von oben. Norden der Ekliptik bleibt oben.
- **Bahnen:** hell hinter dem Körper, dann verblassend. Feines Raster in der
  Ekliptik mit beschrifteten Entfernungsringen, dessen Stufe dem Zoom folgt.
- **Körper:** Texturen, Beleuchtung und Saturnringe aus der Schiffsansicht;
  klein als Punkt mit Ring in ihrer Farbe. Sternenhimmel gedämpft dahinter.
- **Route:** Schub, Wende, Bremsen in eigenen Farben; Marken für Wende und
  Ankunft mit Datum; Ort des Ziels bei der Ankunft als Umriss. Vorschau ohne
  Autopilot und geflogene Spur bleiben unterscheidbar.
- **Umlaufbahn:** Nahe einem Körper stehen tiefster und höchster Punkt an der
  Bahn, bei Absturzkurs auch der Aufschlagpunkt.
- **Anklicken:** Klick auf einen Körper oder seinen Namen setzt den Fokus und
  öffnet ein Feld: Entfernung, Tempo relativ, Funklaufzeit. Im freien Spiel
  zusätzlich „Als Ziel wählen“: setzt nur das Ziel des nächsten Flugs (wie die
  Taste Z), Enter plant wie bisher.
- **Anzeigen:** kompakte Felder im Stil des HUD statt Textblock, Deutsch und
  Englisch, passend von 640x360 bis groß und mit der Größeneinstellung.

## Grenzen
- Flugphysik, Tasten und bestehende Spielstände bleiben. Alte Stände mit
  Kartenausschnitt bleiben ladbar.
- Lernmodus: Die Karte zeigt nichts, was dort noch gesperrt ist.
- Rechnen in `f64` relativ zum Fokus, erst fertige Werte werden `f32`: kein
  Zittern nah am Planeten. Logik (Projektion, Zoom, Treffer, Bahnpunkte, Raster,
  Beschriftung ohne Überlappung) engine-frei und getestet in `mission`.
- Nicht dabei: Kurse von Hand planen, Asteroiden, Stationen (die Liste der
  anzeigbaren Dinge soll sie später aufnehmen können).
- Bildzeit der Karte nicht schlechter als die der Schiffsansicht.
