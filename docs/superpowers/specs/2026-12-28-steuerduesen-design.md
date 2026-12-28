# Steuerdüsen und Wendigkeit

**Warum:** Das Schiff dreht zu träge (180° in 100 s), und keine Düse ist
sichtbar in Betrieb. Vom Nutzer gewählt: mittlere Wendigkeit, etwa 23 s.

## Verhalten
- Drehen: 2 °/s², höchstens 10 °/s. 180° aus der Ruhe in die Ruhe: 23 s.
- Schub der Düsen von Hand 0,5 m/s², im Autopiloten weiter 0,05 m/s².
- Es zünden genau die Düsen, deren Kraft oder Moment zur verlangten Bewegung
  passt, von Hand und im Autopiloten. Beim Abbremsen die gegenüberliegenden.
- Drehen kostet weiterhin keinen Treibstoff (eigenes Thema).

## Aufbau
- `sim`: neue Grenzen; `Vessel::activity()` meldet Haupttriebwerk,
  Düsenbeschleunigung und Winkelbeschleunigung (Körpersystem) des nächsten
  Regelschritts. Ersetzt das Ablesen am Treibstoff in `mission::voyage`.
- `mission::thrusters`: Tabelle der Düsen (Ort, Strahlrichtung im
  Körpersystem) und Verteilung auf Stärken 0 bis 1, geglättet in Echtzeit.
- `game`: ein kurzer, bläulich-weißer Strahl je Düse, additiv.
- Modell: vier abstehende Blöcke am Bug, vier am Heck. Die Tabelle muss zum
  Modell passen, geprüft in `kestrel_glb.rs`.

## Alternativen
40 s (schweres Schiff) und 12 s (über 1 g an Bug und Heck), beide verworfen.
