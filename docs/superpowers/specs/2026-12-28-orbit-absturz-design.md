# Orbit und Absturz (Stufe 1 und 2)

**Warum:** Der Nutzer will Planeten umrunden und bei zu langsamer Bahn
abstürzen. Die Schwerkraft wirkt schon, es fehlen Aufschlag, Anzeige und Hilfe
beim Einschwenken. Stufe 3 (Luftwiderstand, Hitze) kommt später.

## Stufe 1: Bahnanzeige und Aufschlag
- Im Einflussbereich eines Körpers (nicht Sonne): Höhe, Umlaufzeit, tiefster
  und höchster Bahnpunkt über der Oberfläche; bei Fluchtbahn ohne höchsten.
- Trifft die Bahn einen Körper: „Kollisionskurs Erde, Aufschlag in 12:40 min“.
  Der Zeitraffer bremst von selbst, zuletzt auf 1x, damit Zeit zum Handeln
  bleibt.
- Jede Berührung (mittlerer Radius) zerstört das Schiff, sanftes Landen gibt es
  nicht. Ort und Zeit hängen nicht von Bildrate oder Zeitraffer ab.
- Danach stehen Uhr und Schiff. Anzeige: „Zerstört: Aufschlag auf der Erde mit
  11,2 km/s“, R startet neu, Enter plant einen neuen Flug.

## Stufe 2: In den Orbit einschwenken (Taste 4)
- Autopilot auf eine Kreisbahn um den Bezugskörper, in der Höhe, in der die
  Geschwindigkeit passt; Bahnebene bleibt. Danach hält er die Bahn.
- Um die Sonne nicht möglich (Hinweis). Reicht Schub oder Treibstoff nicht, um
  vor dem Aufschlag einzuschwenken, warnt er, versucht es aber.
- M, N und P übernehmen wie bisher.

## Explosion
- Das Schiff glüht nach der Berührung rund 1 s auf, dann Blitz, Feuerball,
  Druckwelle, Trümmer mit Funken, langes Verglimmen. Verlauf als reine Funktion
  der Zeit in `mission::blast`, `game` zeichnet nur.
- Die Kamera bleibt über der Oberfläche und geht etwas zurück.
