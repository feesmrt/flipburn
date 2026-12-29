# Raumstationen aus einem Baukasten

Auftrag des Nutzers vom 29.12.2026: eine Station, die um die Erde kreist und zum
Andocken geeignet ist; wiederverwendbare Teile, weil es mehrere Stationen geben
soll, die unterschiedlich aussehen. Dieser Entwurf ist der Vorschlag dazu.

## Wege
- **A (gewählt): Baukasten als Blender-Skripte im Repo**, `tools/station`. Teile
  mit genormten Anschlüssen, jede Station ist eine kurze Bauliste.
- B: Jede Station einzeln modellieren. Mehr Eigenheit, jede kostet voll.
- C: Stationen im Spiel zur Laufzeit zusammenwürfeln. Später möglich, denn das
  Spiel kann dieselben Teile und Baulisten lesen.

## Baukasten
- Genormter Anschluss mit Ort, Richtung und Größe (groß: Rumpf, klein: Geräte).
  Teile hängen nur über Anschlüsse aneinander, Durchdringungen meldet das Skript.
- Teile, jeweils mit wenigen Maßen einstellbar: Knoten, Röhre, Gitterträger,
  Wohnring mit Speichen und Lager, Wohnzylinder, Andockturm, Andockarm,
  Tankbündel, Solarflügel, Radiator, Frachtgestell, Antennen, Leitstand mit
  Fenstern, Werftgerüst, Lichter.
- Wiederkehrende Teile teilen sich Netz und Texturen. Eine Kennfarbe und
  Beschriftung je Station.

## Andocken
- Gegenstück zum achteckigen Andockmodul der Kestrel (seitlich, -Y-Seite,
  `tools/ship/rumpf.py`, `schleuse`). Jeder Andockplatz hat einen benannten
  Punkt mit Lage und Anflugrichtung, der ins Modell exportiert wird.
- Die 100 m lange Kestrel muss an jedem Platz mit mindestens 15 m Luft liegen und
  gerade anfliegen können. Das Skript prüft es mit dem echten Schiffsmodell.
- Peilmarken und Lichter zeigen die Anflugachse.

## Drei Stationen
1. **Erde, Verkehrsknoten:** drehender Wohnring um eine ruhende Achse, Andockturm
   mit mindestens vier Plätzen, große Solarflügel. Etwa 400 m.
2. **Tanklager:** langer Gitterträger mit Tankbündeln, Radiatoren, zwei Plätze,
   kaum bewohnt. Unsymmetrisch.
3. **Werft/Außenposten:** kompakter Kern, offenes Gerüst, Frachtgestelle,
   Leitstand.

Man soll sie am Umriss sofort auseinanderhalten. Formensprache der Kestrel
(facettierte Schalen, Anthrazit, gebrochenes Weiß, Ocker), eigener Entwurf ohne
Formen, Namen oder Zeichen aus Vorlagen.

## Vorgaben für später
- Meter, Ursprung im Schwerpunkt, Drehachse des Rings auf +X, Ring als eigener
  Knoten, damit er sich im Spiel drehen kann. 2 U/min bei 220 m Radius sind etwa
  1 g; kleiner Ring entsprechend weniger, die Zahl steht in der Bauliste.
- Höchstens 300.000 Dreiecke je Station, `.glb`, keine fremden Modelle.

## Ablauf
Zuerst Renderbilder zur Abnahme durch den Nutzer. Umlaufbahn um die Erde,
Einbau in `game` und Andocken kommen danach mit eigenen Entwürfen.

## Stand 29.12.2026: Baukasten gebaut, Abnahme der Bilder offen
Umgesetzt in `tools/station`. Ergänzungen und Abweichungen:
- Andockarme sind 32 m lang. Die Radiatoren der Kestrel reichen 13,7 m über
  die Ringfläche zur Station hin, dazu kommen die 15 m Luft.
- Von den 15 m ausgenommen ist nur der eigene Arm: alles innerhalb von 4,9 m um
  die Andockachse hinter der Ringfläche. Er hält 3,4 m zum Schiff.
- Verkehrsknoten: Ring mit 100 m mittlerem Radius (Boden 104 m), bei 2 U/min
  0,47 g.
- Der Ursprung liegt noch im ersten Teil der Bauliste, nicht im Schwerpunkt;
  beim Export zu verschieben.
- Jeder Andockplatz ist ein Leerobjekt `<station>.dock_<n>`: X = Anflugachse
  (von der Station weg), Z = Richtung der Schiffsnase. Der Ring hängt am Knoten
  `hub.ring`.
