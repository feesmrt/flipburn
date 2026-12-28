# Planeten mit Karten, Atmosphäre und Ringen

Vorschlag und Kartenquelle vom Nutzer am 28.12.2026 angenommen. Der Himmel
(Milchstraße, Farbnebel) folgt danach mit eigenem Entwurf.

## Ziel
Himmelskörper sollen aus der Schiffsansicht echt aussehen und richtig stehen.

## Teile
- **Drehung (`sim`):** Pollage und Drehwinkel jedes Körpers nach den
  IAU-Werten als Funktion der Zeit, in Ekliptik J2000. Der Mond zeigt der Erde
  dadurch dieselbe Seite.
- **Licht:** je Körper die eigene Richtung zur Sonne. Eine gemeinsame Lampe
  gäbe falsche Phasen, weil ferne Körper herangeholt werden. Deshalb ein eigenes
  Material mit der Sonnenrichtung als Wert.
- **Oberfläche:** Karten aus `crates/game/assets/planets`, Farben etwas
  zurückgenommen. Erde mit Wolken, Nachtlichtern, Wasserglanz.
- **Atmosphäre:** feiner Saum, zur Sonne hin heller. Venus, Erde, Mars,
  Gasplaneten sehr schwach. Merkur und Mond ohne.
- **Saturnringe:** halbtransparent, Schatten des Planeten auf den Ringen und
  der Ringe auf dem Planeten.
- **Namensnennung:** in der Hilfe (Taste 0) und in `README.md`.

## Wege
- **Eigenes Material mit WGSL (gewählt):** richtige Phasen, ein Durchgang.
- `StandardMaterial` mit Lampe: falsche Phasen.
- Licht weiter in Eckenfarben: verträgt sich nicht mit Drehung und Karten.

## Grenzen
Karten erst laden, wenn der Körper groß genug zu sehen ist. Kleine Körper
bleiben Punkte in ihrer Farbe. Karte, Steuerung und Physik bleiben unverändert.
