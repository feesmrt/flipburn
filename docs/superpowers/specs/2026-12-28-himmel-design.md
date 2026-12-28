# Himmel mit Milchstraße und Farbnebeln

Variante 2 („leicht überhöht“) vom Nutzer am 28.12.2026 gewählt.

## Ziel
Der Himmel soll Tiefe haben, ohne vom Schiff abzulenken.

## Teile
- **Milchstraße:** Band an der wahren Stelle (galaktischer Pol J2000), heller
  und breiter zum Zentrum im Schützen, mit dunklen Staubwolken.
- **Farbnebel:** drei bis fünf, klein, schwach, weit auseinander, selbst
  erzeugt. Sie sind erfunden, keine Nachbildung bestimmter Aufnahmen.
- **Sterne:** weiter erfunden, zur Milchstraße hin dichter.
- **Spiegelung:** Das Schiff spiegelt denselben Himmel, dazu wie bisher die
  Sonnenseite.

## Weg
Rechnung in `mission` (ohne Engine, getestet), beim Start im Hintergrund als
Würfelkarte erzeugt. Gewählt gegen ein fertiges Bild (Lizenz, Größe, Sterne
doppelt) und gegen Rauschen im Shader (kostet in jedem Bild Zeit).

## Grenzen
Schwarz bleibt überwiegend schwarz, Anzeige und Marken bleiben lesbar, keine
Farbstufen im dunklen Verlauf. Karte, Steuerung und Physik unverändert.
