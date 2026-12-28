# HUD: Kurslinse und Ausrichthilfen

**Warum:** Der Nutzer will prograd, retrograd usw. richtig einstellen können,
wie in Kerbal Space Program, aber deutlich moderner und nicht als Kopie.

## Ansätze
- **A, Kurslinse (gewählt):** flache Scheibe unten in der Mitte, Mitte = Nase.
- B, Ring um das Schiff im Raum: filmischer, aber vom Blickwinkel abhängig.
- Kugel wie im Vorbild: verworfen, wäre eine Kopie.

## Kurslinse
- Der Abstand von der Mitte zeigt den Winkel zur Nase: `r = R·(Winkel/180°)^0,55`,
  Rand = genau hinter dem Schiff. Ringe bei 10°, 30°, 90°. Oben auf der Scheibe
  ist oben am Schiff (+Z), rechts ist Steuerbord (-Y): W/S/A/D bewegen die
  Marken so, wie sich die Nase dreht. Rollen dreht die Scheibe.
- Marken mit eigenen Zeichen: prograd (Raute mit Punkt, Türkis), retrograd
  (Raute mit Strich, Bernstein), Ziel (Eckwinkel, Koralle), Normal/Antinormal
  (Winkel, Blau), Radial aus/ein (Kreis, Blau; ein gestrichelt).
- Bögen: links Schub, rechts Treibstoff/Delta-v. Daneben Zahlen: Tempo zum
  Bezugskörper, Schub, Delta-v, Höhe, tiefster/höchster Bahnpunkt, Winkel zur
  gewählten Richtung, Drehrate.
- Oben links Datum, Zeitraffer, Modus; oben rechts das Ziel. Warnungen groß
  über der Scheibe. Ersetzt in der Schiffsansicht den Textblock; Karte bleibt.
- Nichts liegt über dem Schiff in der Bildmitte.

## Ausrichthilfen
- 5 prograd, 6 retrograd, 7 Ziel, 8 normal, 9 radial nach außen; Shift bei 7
  bis 9 die Gegenrichtung. Nochmal dieselbe Taste schaltet ab.
- Das Schiff dreht sich dorthin und hält die Richtung, auch wenn sie wandert.
  Schub und Schieben bleiben beim Spieler. Drehen von Hand schaltet sie ab.
- Aus dem antriebslosen Flug schaltet die Taste auf Handsteuerung mit Schub 0;
  Autopilot und Orbit werden nie nebenbei verlassen (Hinweis).
- Bezugskörper wird beim Einschalten gemerkt.
